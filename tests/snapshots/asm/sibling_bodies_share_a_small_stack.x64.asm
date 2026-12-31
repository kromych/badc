
sibling_bodies_share_a_small_stack.x64:	file format elf64-x86-64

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

<fill>:
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	imull	$0x7, %eax, %ecx
               	addl	%edx, %ecx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	retq

<sum>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movzbq	(%rdi,%rax), %rdx
               	xorl	%eax, %edx
               	addl	%edx, %ecx
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<walk>:
               	subq	$0x248, %rsp            # imm = 0x248
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rbx, %rdx
               	leaq	0x10(%rsp), %rdi
               	movl	$0x40, %esi
               	callq	<addr>
               	movq	%rbx, %rdx
               	leaq	0x50(%rsp), %rdi
               	movl	$0x200, %esi            # imm = 0x200
               	callq	<addr>
               	leaq	0x50(%rsp), %rdi
               	movl	$0x200, %esi            # imm = 0x200
               	callq	<addr>
               	movq	%rax, %rbp
               	leal	(%rbx,%rbx,2), %edx
               	leaq	0x50(%rsp), %rdi
               	movl	$0x200, %esi            # imm = 0x200
               	callq	<addr>
               	leaq	%cs:0x50(%rsp), %rdi
               	movl	$0x200, %esi            # imm = 0x200
               	callq	<addr>
               	xorl	$0x1, %eax
               	subl	%eax, %ebp
               	leal	(%rbx,%rbx,4), %edx
               	leaq	0x50(%rsp), %rdi
               	movl	$0x200, %esi            # imm = 0x200
               	callq	<addr>
               	leaq	0x50(%rsp), %rdi
               	movl	$0x200, %esi            # imm = 0x200
               	callq	<addr>
               	xorl	$0x2, %eax
               	addl	%eax, %ebp
               	leal	(%rbx,%rbx,8), %edx
               	leaq	0x50(%rsp), %rdi
               	movl	$0x200, %esi            # imm = 0x200
               	callq	<addr>
               	leaq	0x50(%rsp), %rdi
               	movl	$0x200, %esi            # imm = 0x200
               	callq	<addr>
               	xorl	$0x3, %eax
               	subl	%eax, %ebp
               	testl	%ebx, %ebx
               	jle	<addr>
               	leal	-0x1(%rbx), %edi
               	callq	<addr>
               	addl	%eax, %ebp
               	leaq	0x10(%rsp), %rdi
               	movl	$0x40, %esi
               	callq	<addr>
               	addl	%ebp, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x248, %rsp            # imm = 0x248
               	retq

<on_the_small_stack>:
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movl	$0x96, %edi
               	callq	<addr>
               	movl	%eax, (%rbx)
               	xorl	%eax, %eax
               	popq	%rbx
               	retq

<main>:
               	subq	$0x68, %rsp
               	movl	$0x0, 0x20(%rsp)
               	leaq	0x28(%rsp), %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x28(%rsp), %rdi
               	movl	$0x20000, %esi          # imm = 0x20000
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	0x28(%rsp), %rsi
               	leaq	-<rip>, %rdx # <addr>
               	leaq	0x20(%rsp), %rcx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	0x18(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	0x20(%rsp), %r10d
               	movq	%r10, 0x8(%rsp)
               	movl	$0x96, %edi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	cmpl	$0x0, 0x20(%rsp)
               	jne	<addr>
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	xorl	%eax, %eax
               	jmp	<addr>
