
walks_over_a_few_elements.x64:	file format elf64-x86-64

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

<leave>:
               	pushq	%rax
               	movq	%rdi, <rip> # <addr>
               	movq	%rsi, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1, %esi
               	callq	<addr>
               	ud2

<digits>:
               	imulq	$0xa, %rdi, %rax
               	imulq	$0xa, %rax, %rax
               	addq	$0x7, %rax
               	retq

<bytes>:
               	subq	$0x38, %rsp
               	movq	%rdi, 0x8(%rsp)
               	movq	$0x2, 0x10(%rsp)
               	movq	$0x3, 0x18(%rsp)
               	movq	$0x3, 0x28(%rsp)
               	movq	$0x1, 0x20(%rsp)
               	imulq	$0x6666667, %rsi, %rcx  # imm = 0x6666667
               	shrq	$0x20, %rcx
               	imulq	$0x28, %rcx, %rcx
               	movq	%rsi, %rdx
               	subq	%rcx, %rdx
               	movzbq	0x8(%rsp,%rdx), %rcx
               	leaq	(%rcx,%rdi), %rdx
               	leaq	0x8(%rsi), %rcx
               	movq	$0x2, 0x20(%rsp)
               	imulq	$0x7, %rdx, %rdi
               	imulq	$0x6666667, %rcx, %rdx  # imm = 0x6666667
               	shrq	$0x20, %rdx
               	imulq	$0x28, %rdx, %rdx
               	subq	%rdx, %rcx
               	movzbq	0x8(%rsp,%rcx), %rcx
               	addq	%rdi, %rcx
               	leaq	0x2(%rcx), %rdx
               	leaq	0x10(%rsi), %rcx
               	movq	$0x3, 0x20(%rsp)
               	imulq	$0x7, %rdx, %rsi
               	imulq	$0x6666667, %rcx, %rdx  # imm = 0x6666667
               	shrq	$0x20, %rdx
               	imulq	$0x28, %rdx, %rdx
               	subq	%rdx, %rcx
               	movzbq	0x8(%rsp,%rcx), %rax
               	addq	%rsi, %rax
               	addq	$0x3, %rax
               	addq	$0x38, %rsp
               	retq

<nested>:
               	pushq	%rax
               	movq	%rdi, %r10
               	movq	%rsi, %r8
               	leaq	-0x1(%rdx), %r9
               	xorl	%esi, %esi
               	movl	$0x1, %ecx
               	movq	%r9, %rax
               	shlq	$0x2, %rax
               	leaq	0x3(%rax), %rdi
               	cmpq	%r8, %rdi
               	jl	<addr>
               	movq	%rcx, %rdx
               	imulq	$0xa, %rdx, %rax
               	leaq	(%rax,%rcx), %rdx
               	callq	<addr>
               	ud2
               	movq	0x18(%r10,%rax,8), %rsi
               	movl	$0x2, %edx
               	testq	%r9, %r9
               	jne	<addr>
               	movl	$0x3, %edx
               	leaq	0x1(%rax), %rdi
               	cmpq	%r8, %rdi
               	jge	<addr>
               	leaq	(%rsi,%rsi,2), %rsi
               	movq	0x8(%r10,%rax,8), %rax
               	addq	%rsi, %rax
               	leaq	(%rax,%rax,2), %rax
               	addq	$0x4, %rax
               	leaq	(%rax,%rax,2), %rax
               	leaq	0x2(%rax), %rsi
               	movl	$0x7, %edi
               	cmpq	$0x7, %r8
               	jg	<addr>
               	xchgq	%rdx, %rcx
               	jmp	<addr>
               	leaq	(%rsi,%rsi,2), %rax
               	addq	$0x8, %rax
               	leaq	(%rax,%rax,2), %rax
               	addq	$0x5, %rax
               	leaq	(%rax,%rax,2), %rax
               	addq	$0x6, %rax
               	popq	%r11
               	retq
               	cmpq	%r8, %rax
               	jl	<addr>
               	movq	%rax, %rdi
               	jmp	<addr>
               	leaq	(%rsi,%rsi,2), %rdx
               	movq	%rdx, %rsi
               	addq	(%r10,%rax,8), %rsi
               	jmp	<addr>

<written>:
               	leaq	0x1(%rdi), %rax
               	leaq	0xca(%rdi), %rcx
               	leaq	(%rdi,%rdi,4), %rdx
               	addq	%rax, %rdx
               	leaq	0x12e(%rdi), %rsi
               	leaq	(%rdx,%rdx,4), %rdx
               	addq	%rdx, %rcx
               	addq	%rdi, %rcx
               	addq	%rcx, %rax
               	addq	%rsi, %rax
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x38, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movq	$0x1, -0x30(%rbp)
               	movq	-0x30(%rbp), %rdi
               	movl	$0x7, %esi
               	callq	<addr>
               	cmpq	$0x6b, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	leaq	-0x28(%rbp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movq	$0x0, 0x20(%rax)
               	xorl	%ebx, %ebx
               	movq	%rbx, %r15
               	shrq	$0x3, %r15
               	movq	-0x30(%rbp), %rax
               	leaq	(%rax,%rax,8), %rdi
               	movq	%rbx, %rsi
               	callq	<addr>
               	movq	%rax, -0x28(%rbp,%r15,8)
               	addq	$0x8, %rbx
               	cmpl	$0x28, %ebx
               	jb	<addr>
               	cmpq	$0x394, -0x28(%rbp)     # imm = 0x394
               	jne	<addr>
               	cmpq	$0x244, -0x20(%rbp)     # imm = 0x244
               	jne	<addr>
               	cmpq	$0x26e, -0x18(%rbp)     # imm = 0x26E
               	jne	<addr>
               	cmpq	$0x219, -0x10(%rbp)     # imm = 0x219
               	jne	<addr>
               	cmpq	$0x29e, -0x8(%rbp)      # imm = 0x29E
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xa, %esi
               	movl	$0x4, %edx
               	movl	$0x4, %ecx
               	callq	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	cmpq	$0xf, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0xb, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x5, %esi
               	movl	$0x1, %edx
               	movl	$0x4, %ecx
               	callq	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	cmpq	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x8c, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0xd, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	-0x30(%rbp), %rdi
               	movl	$0x2, %esi
               	callq	<addr>
               	cmpq	$0x220, %rax            # imm = 0x220
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
