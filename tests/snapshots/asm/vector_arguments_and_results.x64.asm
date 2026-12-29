
vector_arguments_and_results.x64:	file format elf64-x86-64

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

<add>:
               	vpaddd	%xmm1, %xmm0, %xmm0
               	retq

<fma4>:
               	vmulps	%xmm1, %xmm0, %xmm0
               	vaddps	%xmm2, %xmm0, %xmm0
               	retq

<neg>:
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	vpsubw	%xmm0, %xmm14, %xmm0
               	retq

<swap>:
               	subq	$0x48, %rsp
               	movq	0x50(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x58(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	%rdi, %rax
               	leaq	(%rsp), %rdx
               	leaq	0x10(%rdx), %rsi
               	leaq	0x20(%rsp), %rcx
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x10(%rcx), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	addq	$0x48, %rsp
               	retq

<spin>:
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	xorl	%ebx, %ebx
               	movups	%xmm1, 0x10(%rsp)
               	cmpl	%ebp, %ebx
               	jge	<addr>
               	callq	<addr>
               	movups	0x10(%rsp), %xmm1
               	incl	%ebx
               	cmpl	%ebp, %ebx
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x48, %rsp
               	subq	$0x20, %rsp
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0xb, %rax
               	jne	<addr>
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x16, %rax
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x21, %rax
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x24, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0
               	vpbroadcastd	<rip>, %xmm1
               	vpbroadcastd	<rip>, %xmm2
               	callq	<addr>
               	vmovaps	%xmm0, %xmm1
               	ucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	vpextrw	$0x0, %xmm0, %eax
               	movswq	%ax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrw	$0x1, %xmm0, %eax
               	movswq	%ax, %rax
               	cmpq	$0x2, %rax
               	jne	<addr>
               	vpextrw	$0x3, %xmm0, %eax
               	movswq	%ax, %rax
               	cmpq	$0x4, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	leaq	0x20(%rsp), %r9
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r9)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	leaq	0x40(%rsp), %rdi
               	callq	<addr>
               	leaq	0x40(%rsp), %rax
               	leaq	0x20(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rcx)
               	movss	0x20(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	0x3c(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0
               	vpbroadcastd	<rip>, %xmm1
               	movl	$0x5, %edi
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x5, %rax
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x8, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
