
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
               	movapd	%xmm0, %xmm3
               	movapd	%xmm2, %xmm0
               	blendvps	%xmm0, %xmm1, %xmm3
               	movapd	%xmm3, %xmm0
               	retq

<blend_var>:
               	movapd	%xmm0, %xmm3
               	movapd	%xmm2, %xmm0
               	pblendvb	%xmm0, %xmm1, %xmm3
               	movapd	%xmm3, %xmm0
               	retq

<main>:
               	subq	$0x38, %rsp
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	callq	<addr>
               	movapd	%xmm0, %xmm3
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	leaq	0x1(%rax), %rdx
               	movb	%dl, (%rsp,%rax)
               	movl	$0x80, %edi
               	testb	$0x1, %al
               	cmoveq	%rcx, %rdi
               	movb	%dil, 0x10(%rsp,%rax)
               	movq	%rdx, %rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	movups	0x10(%rsp), %xmm2
               	movups	%xmm3, 0x20(%rsp)
               	movq	%rcx, %xmm0
               	callq	<addr>
               	movups	0x20(%rsp), %xmm3
               	vmovaps	%xmm3, %xmm1
               	ucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x1, %xmm3, %xmm1 # xmm1 = xmm3[1,0,0,0]
               	ucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x2, %xmm3, %xmm1 # xmm1 = xmm3[2,0,0,0]
               	ucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x3, %xmm3, %xmm1 # xmm1 = xmm3[3,0,0,0]
               	ucomiss	<rip>, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x38, %rsp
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
