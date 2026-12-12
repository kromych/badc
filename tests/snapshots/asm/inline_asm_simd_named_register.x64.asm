
inline_asm_simd_named_register.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<blend_yz>:
               	xorpd	%xmm0, %xmm1
               	xorpd	%xmm1, %xmm0
               	xorpd	%xmm0, %xmm1
               	xorpd	%xmm0, %xmm2
               	xorpd	%xmm2, %xmm0
               	xorpd	%xmm0, %xmm2
               	blendvps	%xmm0, %xmm2, %xmm1
               	movapd	%xmm1, %xmm0
               	retq

<blend_var>:
               	xorpd	%xmm0, %xmm1
               	xorpd	%xmm1, %xmm0
               	xorpd	%xmm0, %xmm1
               	xorpd	%xmm0, %xmm2
               	xorpd	%xmm2, %xmm0
               	xorpd	%xmm0, %xmm2
               	pblendvb	%xmm0, %xmm2, %xmm1
               	movapd	%xmm1, %xmm0
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %r9
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x20(%rsp), %rcx
               	leaq	<rip>, %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	%r9, %r10
               	movups	(%r10), %xmm0
               	movq	%rax, %r10
               	movups	(%r10), %xmm1
               	movq	%rcx, %r10
               	movups	(%r10), %xmm2
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	leaq	0x1(%rax), %rdx
               	movb	%dl, 0x10(%rsp,%rax)
               	movl	$0x80, %edi
               	testb	$0x1, %al
               	cmoveq	%rcx, %rdi
               	movb	%dil, 0x20(%rsp,%rax)
               	movq	%rdx, %rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	(%rsp), %r9
               	leaq	0x10(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	movups	%xmm1, 0x30(%rsp)
               	movq	%r9, %r10
               	movups	(%r10), %xmm0
               	movq	%rax, %r10
               	movups	(%r10), %xmm1
               	movq	%rcx, %r10
               	movups	(%r10), %xmm2
               	callq	<addr>
               	movups	0x30(%rsp), %xmm1
               	vmovaps	%xmm1, %xmm2
               	ucomiss	<rip>, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x1, %xmm1, %xmm2 # xmm2 = xmm1[1,0,0,0]
               	ucomiss	<rip>, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x2, %xmm1, %xmm2 # xmm2 = xmm1[2,0,0,0]
               	ucomiss	<rip>, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	ucomiss	<rip>, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	vpextrb	$0x0, %xmm0, %eax
               	vpextrb	$0x1, %xmm0, %ecx
               	addl	%ecx, %eax
               	vpextrb	$0xe, %xmm0, %ecx
               	addl	%ecx, %eax
               	vpextrb	$0xf, %xmm0, %ecx
               	addl	%ecx, %eax
               	addl	$0x18, %eax
               	jmp	<addr>
