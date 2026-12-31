
alloca_spill_arith.x64:	file format elf64-x86-64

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

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movl	$0x10000, %eax          # imm = 0x10000
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rax
               	subq	%r11, %rax
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rax, %rsp
               	movzbq	<rip>, %r14 # <addr>
               	movb	%r14b, (%rax)
               	movzbq	<rip>, %rcx # <addr>
               	movb	%cl, 0x1(%rax)
               	movzbq	<rip>, %rdx # <addr>
               	movb	%dl, 0x2(%rax)
               	movzbq	<rip>, %rsi # <addr>
               	movb	%sil, 0x3(%rax)
               	movzbq	<rip>, %rdi # <addr>
               	movb	%dil, 0x4(%rax)
               	movzbq	<rip>, %r15 # <addr>
               	movb	%r15b, 0x5(%rax)
               	movzbq	<rip>, %r8 # <addr>
               	movb	%r8b, 0xffff(%rax)
               	movzbq	(%rax), %r8
               	movzbq	0xffff(%rax), %r9
               	leal	(%r8,%r9), %r10d
               	movq	%r10, -0x18(%rbp)
               	movzbq	0x2(%rax), %r8
               	movzbq	0x3(%rax), %rax
               	leal	(%r8,%rax), %r10d
               	movq	%r10, -0x20(%rbp)
               	leaq	(%r14,%rcx), %r8
               	leaq	(%r8,%r8,2), %r9
               	leaq	(%rdx,%rsi), %rax
               	leaq	(%rax,%rax,4), %r10
               	cmpl	%eax, %r8d
               	movq	%r10, %r13
               	cmovlq	%r9, %r13
               	leal	(%r14,%rcx), %r11d
               	addl	%edx, %r11d
               	addl	%esi, %r11d
               	addl	%edi, %r11d
               	addl	%r15d, %r11d
               	addl	%r8d, %r11d
               	leal	(%r11,%rax), %ebx
               	leaq	(%rdi,%r15), %r11
               	addl	%r11d, %ebx
               	addl	%r9d, %ebx
               	leal	(%rbx,%r10), %r12d
               	imulq	$0x7, %r11, %rbx
               	addl	%ebx, %r12d
               	addl	%r12d, %r13d
               	cmpl	%r11d, %eax
               	movq	%rbx, %r12
               	cmovlq	%r10, %r12
               	addl	%r12d, %r13d
               	cmpl	%r8d, %r11d
               	movq	%r9, %r12
               	cmovlq	%rbx, %r12
               	addl	%r12d, %r13d
               	cmpl	%ecx, %r14d
               	setl	%r14b
               	movzbq	%r14b, %r14
               	cmpl	%edx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	addl	%r14d, %ecx
               	cmpl	%esi, %edx
               	setl	%dl
               	movzbq	%dl, %rdx
               	addl	%edx, %ecx
               	cmpl	%edi, %esi
               	setl	%dl
               	movzbq	%dl, %rdx
               	addl	%edx, %ecx
               	cmpl	%r15d, %edi
               	setl	%dl
               	movzbq	%dl, %rdx
               	addl	%edx, %ecx
               	cmpl	%eax, %r8d
               	setg	%dl
               	movzbq	%dl, %rdx
               	addl	%edx, %ecx
               	cmpl	%r11d, %eax
               	setg	%al
               	movzbq	%al, %rax
               	addl	%ecx, %eax
               	cmpl	%r10d, %r9d
               	setne	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %eax
               	cmpl	%ebx, %r10d
               	setne	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %eax
               	cmpl	%r9d, %ebx
               	setne	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %eax
               	addl	%r13d, %eax
               	cmpl	$0xe0, %eax
               	jne	<addr>
               	movq	-0x18(%rbp), %rax
               	cmpl	$0x8, %eax
               	jne	<addr>
               	movq	-0x20(%rbp), %rax
               	cmpl	$0x7, %eax
               	jne	<addr>
               	movl	$0x2a, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x1, %eax
               	jmp	<addr>
