
atomic_contention.x64:	file format elf64-x86-64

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

<worker>:
               	subq	$0x18, %rsp
               	movl	$0x1, %eax
               	movl	%edi, %ecx
               	shlxq	%rcx, %rax, %r10
               	xorl	%r9d, %r9d
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	(%rdi), %rcx
               	leaq	<rip>, %rax # <addr>
               	movl	$0x1, %edx
               	lock
               	addq	%rdx, (%rax)
               	leaq	<rip>, %rax # <addr>
               	lock
               	subq	%rdx, (%rax)
               	leaq	<rip>, %rax # <addr>
               	lock		addw	%dx, (%rax)
               	leaq	<rip>, %r8 # <addr>
               	movq	%r9, (%rsp)
               	lock
               	xorl	%r10d, (%r8)
               	lock
               	xorl	%r10d, (%r8)
               	movq	(%rsp), %r9
               	jmp	<addr>
               	movq	%rax, %rcx
               	leaq	0x1(%rcx), %r8
               	movq	%r10, (%rsp)
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%r8, (%rdi)
               	nopw	%cs:(%rax,%rax)
               	cmpq	%rcx, %rax
               	movq	(%rsp), %r10
               	jne	<addr>
               	movq	%rdx, %rax
               	xchgl	%eax, (%rsi)
               	testl	%eax, %eax
               	jne	<addr>
               	addq	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	%eax, (%rsi)
               	leaq	<rip>, %rcx # <addr>
               	movq	%rdx, %rax
               	xchgb	%al, (%rcx)
               	testb	$-0x1, %al
               	jne	<addr>
               	addq	$0x1, <rip> # <addr>
               	leaq	<rip>, %rax # <addr>
               	xorl	%ecx, %ecx
               	movb	%cl, (%rax)
               	incl	%r9d
               	cmpl	$0x2710, %r9d           # imm = 0x2710
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x28, %rsp
               	pushq	%r12
               	pushq	%rbx
               	xorl	%edi, %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%r12, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%r12, %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %r12
               	testq	%rbx, %rbx
               	je	<addr>
               	testq	%r12, %r12
               	jne	<addr>
               	movl	$0x66, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	callq	*%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x8(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	movl	$0x1, %ecx
               	callq	*%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	movl	$0x2, %ecx
               	callq	*%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rax
               	leaq	0x18(%rax), %rdi
               	xorl	%esi, %esi
               	leaq	-<rip>, %rdx # <addr>
               	movl	$0x3, %ecx
               	callq	*%rbx
               	testl	%eax, %eax
               	jne	<addr>
               	movq	0x10(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%r12
               	movq	0x18(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%r12
               	movq	0x20(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%r12
               	movq	0x28(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	*%r12
               	cmpq	$0x9c40, <rip> # imm = 0x9C40
                                                # <addr>
               	je	<addr>
               	movl	$0x67, %eax
               	jmp	<addr>
               	cmpq	$0x9c40, <rip> # imm = 0x9C40
                                                # <addr>
               	je	<addr>
               	movl	$0x68, %eax
               	jmp	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x69, %eax
               	jmp	<addr>
               	cmpw	$0x9c40, <rip> # imm = 0x9C40
                                                # <addr>
               	je	<addr>
               	movl	$0x6a, %eax
               	jmp	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x6b, %eax
               	jmp	<addr>
               	cmpq	$0x9c40, <rip> # imm = 0x9C40
                                                # <addr>
               	je	<addr>
               	movl	$0x6c, %eax
               	jmp	<addr>
               	cmpq	$0x9c40, <rip> # imm = 0x9C40
                                                # <addr>
               	je	<addr>
               	movl	$0x6d, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
