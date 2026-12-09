
a_pointer_member_of_a_struct_argument_reaches_the_callers_object.x64:	file format elf64-x86-64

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

<put>:
               	movl	$0x2a, 0x4(%rdi)
               	retq

<get>:
               	movl	0x4(%rdi), %eax
               	retq

<fill>:
               	xorl	%eax, %eax
               	cmpq	$0x8, %rsi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm1
               	vpbroadcastq	%xmm1, %ymm1
               	movl	$0xa, %r11d
               	vmovq	%r11, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm3
               	leaq	(%rdi,%rcx), %r8
               	vmovups	%ymm3, (%r8)
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	nopl	(%rax)
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	cmpq	%rsi, %rax
               	jge	<addr>
               	leaq	0xa(%rax), %rcx
               	movq	%rcx, (%rdi,%rax,8)
               	incq	%rax
               	vzeroupper
               	nopl	(%rax,%rax)
               	cmpq	%rsi, %rax
               	jl	<addr>
               	retq

<sum>:
               	xorl	%eax, %eax
               	cmpq	$0x8, %rsi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpq	%rsi, %rax
               	jge	<addr>
               	addq	(%rdi,%rax,8), %rcx
               	incq	%rax
               	vzeroupper
               	nopl	(%rax)
               	cmpq	%rsi, %rax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<main>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	callq	<addr>
               	cmpl	$0x2a, 0x4(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	callq	<addr>
               	cmpl	$0x2a, 0xc(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	movl	$0x7, 0x14(%rsp)
               	callq	<addr>
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x28(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movq	$0x0, 0x10(%rdi)
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0xa, 0x28(%rsp)
               	jne	<addr>
               	cmpq	$0xc, 0x38(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movq	$0x9, 0x18(%rsp)
               	movl	$0x2, %esi
               	callq	<addr>
               	cmpq	$0xf, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
