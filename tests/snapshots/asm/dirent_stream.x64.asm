
dirent_stream.x64:	file format elf64-x86-64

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
               	subq	$0x128, %rsp            # imm = 0x128
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x10, %rsp
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rax, %rbp
               	testq	%rbp, %rbp
               	jne	<addr>
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rax, %rbp
               	testq	%rbp, %rbp
               	jne	<addr>
               	leaq	<rip>, %rbp
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	callq	<addr>
               	cmpl	$0x11, (%rax)
               	jne	<addr>
               	cmpl	$0x3e8, %ebx            # imm = 0x3E8
               	je	<addr>
               	incl	%ebx
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rax, %r14
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, %r9
               	movq	%rbx, (%rsp)
               	movq	%rbp, %rcx
               	movq	%r14, %r8
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x200, %esi            # imm = 0x200
               	leaq	<rip>, %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1c0, %esi            # imm = 0x1C0
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x258, %esi            # imm = 0x258
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %rdi
               	testq	%rdi, %rdi
               	jne	<addr>
               	movl	$0x2, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x128, %rsp            # imm = 0x128
               	retq
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x258, %esi            # imm = 0x258
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %rdi
               	testq	%rdi, %rdi
               	jne	<addr>
               	movl	$0x3, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x128, %rsp            # imm = 0x128
               	retq
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %r14
               	testq	%r14, %r14
               	jne	<addr>
               	movl	$0x4, %ebx
               	callq	<addr>
               	movl	$0x0, (%rax)
               	testl	%ebx, %ebx
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x258, %esi            # imm = 0x258
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x2, (%rax)
               	je	<addr>
               	movl	$0xb, %ebx
               	callq	<addr>
               	movl	$0x0, (%rax)
               	testl	%ebx, %ebx
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x258, %esi            # imm = 0x258
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	cmpl	$0x14, (%rax)
               	je	<addr>
               	movl	$0xc, %ebx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x258, %esi            # imm = 0x258
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x258, %esi            # imm = 0x258
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rbx, %rax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x128, %rsp            # imm = 0x128
               	retq
               	xorl	%ebx, %ebx
               	movq	%rbx, %r15
               	jmp	<addr>
               	incl	%r15d
               	leaq	0x13(%rbp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rbx, %rcx
               	orq	$0x1, %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	leaq	0x13(%rbp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rbx, %rcx
               	orq	$0x2, %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	leaq	0x13(%rbp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rbx, %rcx
               	orq	$0x4, %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	leaq	0x13(%rbp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rbx, %rcx
               	orq	$0x8, %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	movq	%r14, %rdi
               	nopl	(%rax)
               	callq	<addr>
               	movq	%rax, %rbp
               	testq	%rbp, %rbp
               	jne	<addr>
               	cmpl	$0x4, %r15d
               	jne	<addr>
               	cmpl	$0xf, %ebx
               	je	<addr>
               	movl	$0x5, %ebx
               	movq	%r14, %rdi
               	callq	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	xorl	%ebp, %ebp
               	movq	%rbp, 0x38(%rsp)
               	jmp	<addr>
               	addl	$0x1, 0x38(%rsp)
               	leaq	0x13(%r15), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rbp, %rcx
               	orq	$0x1, %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbp
               	leaq	0x13(%r15), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rbp, %rcx
               	orq	$0x2, %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbp
               	leaq	0x13(%r15), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rbp, %rcx
               	orq	$0x4, %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbp
               	leaq	0x13(%r15), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rbp, %rcx
               	orq	$0x8, %rcx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbp
               	movq	%r14, %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	testq	%r15, %r15
               	jne	<addr>
               	movq	0x38(%rsp), %rax
               	cmpl	$0x4, %eax
               	jne	<addr>
               	cmpl	$0xf, %ebp
               	je	<addr>
               	movl	$0x6, %ebx
               	movq	%r14, %rdi
               	callq	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	testq	%r15, %r15
               	jne	<addr>
               	movl	$0x7, %ebx
               	movq	%r14, %rdi
               	callq	<addr>
               	movq	%rax, %rbp
               	testl	%ebx, %ebx
               	jne	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	testq	%r15, %r15
               	jne	<addr>
               	movl	$0x8, %ebx
               	movq	%r14, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	movl	$0xa, %ebx
               	jmp	<addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	leaq	0x13(%r15), %rsi
               	leaq	0x48(%rsp), %rdi
               	callq	<addr>
               	movq	%r14, %rdi
               	movq	%rbp, %rsi
               	callq	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	0x13(%rax), %rdi
               	leaq	0x48(%rsp), %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9, %ebx
               	jmp	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	movl	$0x1, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x128, %rsp            # imm = 0x128
               	retq
