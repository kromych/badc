
vla_parameter.x64:	file format elf64-x86-64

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

<rows>:
               	movslq	%edi, %rdi
               	leaq	(%rsi,%rdi), %rax
               	subq	%rsi, %rax
               	cmpq	%rdi, %rax
               	sete	%al
               	movzbq	%al, %rax
               	retq

<sum>:
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%edi, %rdi
               	movq	%rsi, %rbp
               	movq	%rdi, %rbx
               	shlq	$0x2, %rbx
               	xorl	%r10d, %r10d
               	movq	%rdi, %rdx
               	andq	$-0x8, %rdx
               	movq	%rdx, %r11
               	shlq	$0x2, %r11
               	vpxor	%xmm1, %xmm1, %xmm1
               	movq	%r10, %rcx
               	xorl	%eax, %eax
               	movq	%r10, %rsi
               	imulq	%rbx, %rsi
               	leaq	(%rbp,%rsi), %r9
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%r10, %rax
               	imulq	%rbx, %rax
               	leaq	(%rbp,%rax), %r8
               	xorl	%eax, %eax
               	vmovaps	%ymm1, %ymm0
               	vpaddd	(%r8,%rax), %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%r11, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	addl	%ecx, %eax
               	movq	%rax, %rcx
               	movq	%rdx, %rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	addl	(%r9,%rax,4), %ecx
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	incq	%r10
               	cmpl	$0x2, %r10d
               	jl	<addr>
               	vzeroupper
               	movslq	%ebx, %rax
               	movq	%rax, %rdx
               	shrq	$0x3e, %rdx
               	addq	%rdx, %rax
               	sarq	$0x2, %rax
               	imull	$0x3e8, %eax, %eax      # imm = 0x3E8
               	addl	%ecx, %eax
               	popq	%rbx
               	popq	%rbp
               	retq

<main>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rcx
               	leaq	0x5(%rcx), %rdx
               	movq	%rdx, %rax
               	subq	%rcx, %rax
               	cmpq	$0x5, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addq	$0xa, %rcx
               	subq	%rdx, %rcx
               	cmpq	$0x5, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shll	%ecx
               	orl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq
