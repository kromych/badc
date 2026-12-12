
always_inline_indirect_call_guard.x64:	file format elf64-x86-64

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

<by_computed_goto>:
               	movslq	%edi, %rdi
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0x55555556, %rdi, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	leaq	(%rax,%rax,2), %rax
               	subq	%rax, %rdi
               	jmpq	*(%rcx,%rdi,8)
               	movl	%esi, %eax
               	leaq	(%rax,%rax,2), %rax
               	movq	%rax, (%rdx)
               	xorl	%eax, %eax
               	retq
               	movq	(%rdx), %rax
               	movl	%esi, %ecx
               	addq	%rcx, %rax
               	movq	%rax, (%rdx)
               	movl	$0x4, %eax
               	jmp	<addr>
               	leal	0x1(%rsi), %eax
               	movl	%eax, %eax
               	leaq	(%rax,%rax,2), %rax
               	movq	%rax, (%rdx)
               	xorl	%eax, %eax
               	jmp	<addr>

<main>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	xorl	%edi, %edi
               	movq	%rdi, 0x18(%rsp)
               	movl	$0x2, %esi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x6, 0x18(%rsp)
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movl	$0x1, %edi
               	movq	%rdi, 0x18(%rsp)
               	movl	$0x2, %esi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	cmpq	$0x3, 0x18(%rsp)
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movq	$0x0, 0x18(%rsp)
               	movl	$0x2, %edi
               	movl	$0x2, %esi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x9, 0x18(%rsp)
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	xorl	%edi, %edi
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	movl	$0x1, %edi
               	leaq	0x4(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0x2, %edi
               	leaq	0x1(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0x3, %edi
               	leaq	0x2(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0x4, %edi
               	leaq	0xf(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0x5, %edi
               	leaq	0x4(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0x6, %edi
               	leaq	0x5(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0x7, %edi
               	leaq	0x6(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0x8, %edi
               	leaq	0x7(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0x9, %edi
               	leaq	0x16(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0xa, %edi
               	leaq	0x9(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	movl	$0xb, %edi
               	leaq	0xa(%rax), %rbx
               	movq	%rdi, 0x18(%rsp)
               	movq	%rdi, %rsi
               	leaq	0x18(%rsp), %rdx
               	callq	<addr>
               	shll	%eax
               	movslq	%eax, %rax
               	addq	0x18(%rsp), %rax
               	addq	%rbx, %rax
               	cmpq	$0x131, %rax            # imm = 0x131
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
