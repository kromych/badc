
call_conv_of_result_types.x64:	file format elf64-x86-64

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

<msf>:
               	leaq	(%rcx,%rcx,4), %rax
               	addq	%rdx, %rax
               	retq

<svf>:
               	leaq	(%rdi,%rdi,2), %rax
               	subq	%rsi, %rax
               	retq

<lookup>:
               	cmpq	$0x7, %rdi
               	jne	<addr>
               	leaq	-<rip>, %rax # <addr>
               	retq
               	xorl	%eax, %eax
               	jmp	<addr>

<lookup2>:
               	cmpq	$0x8, %rdi
               	jne	<addr>
               	leaq	-<rip>, %rax # <addr>
               	retq
               	xorl	%eax, %eax
               	jmp	<addr>

<block_prototypes>:
               	subq	$0x10, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	movl	$0x7, %edi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*%rax
               	imulq	$0x64, %rax, %r14
               	movl	$0x8, %edi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	*%rax
               	addq	%r14, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x10, %rsp
               	retq
               	movq	$-0x1, %rax
               	jmp	<addr>
               	movq	$-0x1, %rax
               	jmp	<addr>

<block_pointers>:
               	subq	$0x10, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*%rax
               	imulq	$0x2710, %rax, %r14     # imm = 0x2710
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	*%rax
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %r14
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*%rax
               	addq	%r14, %rax
               	subq	$0x17, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x10, %rsp
               	retq

<nested_declarator>:
               	subq	$0x10, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*%rax
               	imulq	$0x64, %rax, %r14
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	*%rax
               	addq	%r14, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x10, %rsp
               	retq

<file_scope>:
               	subq	$0x10, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	movl	$0x7, %edi
               	callq	*<rip> # <addr>
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*%rax
               	imulq	$0x2710, %rax, %r14     # imm = 0x2710
               	movl	$0x7, %edi
               	callq	<addr>
               	movq	%rbx, %rcx
               	movq	%rbp, %rdx
               	callq	*%rax
               	imulq	$0x64, %rax, %rax
               	addq	%rax, %r14
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rsi
               	callq	*%rax
               	addq	%r14, %rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x10, %rsp
               	retq

<through_parameter>:
               	subq	$0x10, %rsp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	%rdi, %rax
               	movq	%rsi, %rbx
               	movl	$0x7, %edi
               	callq	*%rax
               	movq	%rbx, %rcx
               	movl	$0x3, %edx
               	callq	*%rax
               	addq	$0x20, %rsp
               	popq	%rbx
               	addq	$0x10, %rsp
               	retq

<main>:
               	pushq	%rax
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x905, %rax            # imm = 0x905
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x385f4, %rax          # imm = 0x385F4
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x905, %rax            # imm = 0x905
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %edi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x38b75, %rax          # imm = 0x38B75
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x4, %esi
               	callq	<addr>
               	cmpq	$0x17, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
               	addb	%al, (%rax)
               	addb	%dh, (%rcx)

<get_ms>:
               	xorl	%eax, %eax
               	cmpq	$0x7, %rdi
               	jne	<addr>
               	leaq	-<rip>, %rax # <addr>
               	retq

<get_sv>:
               	xorl	%eax, %eax
               	cmpq	$0x8, %rdi
               	jne	<addr>
               	leaq	-<rip>, %rax # <addr>
               	retq
