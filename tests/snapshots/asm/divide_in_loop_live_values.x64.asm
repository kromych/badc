
divide_in_loop_live_values.x64:	file format elf64-x86-64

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

<sum_div_mod>:
               	movq	%rdx, %rsi
               	xorl	%ecx, %ecx
               	movq	%rcx, %r8
               	movl	(%rdi,%rcx,4), %r9d
               	movl	%r9d, %eax
               	cltd
               	idivl	%esi
               	movq	%rax, %r10
               	movl	%r9d, %eax
               	cltd
               	idivl	%esi
               	leal	(%r10,%rdx), %eax
               	leal	(%r8,%rax), %r9d
               	movl	0x4(%rdi,%rcx,4), %r8d
               	movl	%r8d, %eax
               	cltd
               	idivl	%esi
               	movq	%rax, %r10
               	movl	%r8d, %eax
               	cltd
               	idivl	%esi
               	leal	(%r10,%rdx), %eax
               	addl	%eax, %r9d
               	movl	0x8(%rdi,%rcx,4), %r8d
               	movl	%r8d, %eax
               	cltd
               	idivl	%esi
               	movq	%rax, %r10
               	movl	%r8d, %eax
               	cltd
               	idivl	%esi
               	leal	(%r10,%rdx), %eax
               	addl	%eax, %r9d
               	movl	0xc(%rdi,%rcx,4), %r8d
               	movl	%r8d, %eax
               	cltd
               	idivl	%esi
               	movq	%rax, %r10
               	movl	%r8d, %eax
               	cltd
               	idivl	%esi
               	leal	(%r10,%rdx), %eax
               	leal	(%r9,%rax), %r8d
               	addq	$0x4, %rcx
               	nopl	(%rax)
               	cmpl	$0x40, %ecx
               	jl	<addr>
               	movq	%r8, %rax
               	retq

<mix>:
               	movq	%rdx, %rcx
               	movl	$0x1, %r8d
               	xorl	%esi, %esi
               	movq	(%rdi,%rsi,8), %r9
               	movq	%r9, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	movq	%rax, %r10
               	movq	%r9, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	imulq	$0x1f, %r8, %r8
               	leaq	0x1(%rdx), %r9
               	movq	%r10, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	leaq	(%r8,%rax), %r9
               	movq	0x8(%rdi,%rsi,8), %r8
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	movq	%rax, %r10
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	imulq	$0x1f, %r9, %r8
               	leaq	0x1(%rdx), %r9
               	movq	%r10, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	leaq	(%r8,%rax), %r9
               	movq	0x10(%rdi,%rsi,8), %r8
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	movq	%rax, %r10
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	imulq	$0x1f, %r9, %r8
               	leaq	0x1(%rdx), %r9
               	movq	%r10, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	leaq	(%r8,%rax), %r9
               	movq	0x18(%rdi,%rsi,8), %r8
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	movq	%rax, %r10
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	imulq	$0x1f, %r9, %r8
               	leaq	0x1(%rdx), %r9
               	movq	%r10, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	addq	%rax, %r8
               	addq	$0x4, %rsi
               	nopl	(%rax)
               	cmpl	$0x40, %esi
               	jl	<addr>
               	movq	%r8, %rax
               	retq

<main>:
               	subq	$0x318, %rsp            # imm = 0x318
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x7, 0x310(%rsp)
               	movq	$0xd, 0x318(%rsp)
               	xorl	%ebx, %ebx
               	movl	$0x1, %ebp
               	movl	$0x9e3779b9, %ecx       # imm = 0x9E3779B9
               	movq	%rbx, %rax
               	imull	$0x25, %eax, %esi
               	subl	$0x384, %esi            # imm = 0x384
               	movl	%esi, 0x10(%rsp,%rax,4)
               	movq	%rax, %rdi
               	imulq	%rcx, %rdi
               	addq	$0x5, %rdi
               	movq	%rdi, 0x110(%rsp,%rax,8)
               	leaq	0x1(%rax), %rdi
               	imull	$0x25, %edi, %r8d
               	subl	$0x384, %r8d            # imm = 0x384
               	movl	%r8d, 0x14(%rsp,%rax,4)
               	imulq	%rcx, %rdi
               	addq	$0x5, %rdi
               	movq	%rdi, 0x118(%rsp,%rax,8)
               	leaq	0x2(%rax), %rdi
               	imull	$0x25, %edi, %r8d
               	subl	$0x384, %r8d            # imm = 0x384
               	movl	%r8d, 0x18(%rsp,%rax,4)
               	imulq	%rcx, %rdi
               	addq	$0x5, %rdi
               	movq	%rdi, 0x120(%rsp,%rax,8)
               	leaq	0x3(%rax), %rsi
               	imull	$0x25, %esi, %edi
               	subl	$0x384, %edi            # imm = 0x384
               	movl	%edi, 0x1c(%rsp,%rax,4)
               	imulq	%rcx, %rsi
               	addq	$0x5, %rsi
               	movq	%rsi, 0x128(%rsp,%rax,8)
               	addq	$0x4, %rax
               	nopl	(%rax)
               	cmpl	$0x40, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x92492493, %edi       # imm = 0x92492493
               	movabsq	$0x4ec4ec4ec4ec4ec5, %r8 # imm = 0x4EC4EC4EC4EC4EC5
               	movslq	0x10(%rsp,%rcx,4), %rax
               	movq	%rax, %rdx
               	imulq	%rdi, %rdx
               	sarq	$0x22, %rdx
               	movq	%rdx, %rsi
               	shrq	$0x3f, %rsi
               	addl	%edx, %esi
               	movq	%rax, %rdx
               	imulq	%rdi, %rdx
               	sarq	$0x22, %rdx
               	movq	%rdx, %r9
               	shrq	$0x3f, %r9
               	addl	%r9d, %edx
               	imull	$0x7, %edx, %edx
               	subl	%edx, %eax
               	addl	%esi, %eax
               	addl	%eax, %ebx
               	imulq	$0x1f, %rbp, %r10
               	movq	0x110(%rsp,%rcx,8), %rsi
               	movq	%rsi, %rax
               	mulq	%r8
               	movq	%rdx, %r9
               	shrq	$0x2, %r9
               	movq	%rsi, %rax
               	mulq	%r8
               	shrq	$0x2, %rdx
               	imulq	$0xd, %rdx, %rax
               	subq	%rax, %rsi
               	incq	%rsi
               	movq	%r9, %rax
               	xorl	%edx, %edx
               	divq	%rsi
               	leaq	(%r10,%rax), %rbp
               	incq	%rcx
               	cmpl	$0x40, %ecx
               	jl	<addr>
               	movl	0x310(%rsp), %edx
               	leaq	0x10(%rsp), %rdi
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpl	%ebx, %eax
               	setne	%bl
               	movzbq	%bl, %rbx
               	movq	0x318(%rsp), %rdx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x40, %esi
               	callq	<addr>
               	cmpq	%rbp, %rax
               	setne	%al
               	movzbq	%al, %rax
               	shll	%eax
               	addl	%ebx, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x318, %rsp            # imm = 0x318
               	retq
