
inlined_struct_return_lifetime.x64:	file format elf64-x86-64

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

<returned_twice>:
               	xorl	%eax, %eax
               	movw	$0xa, <rip> # <addr>
               	retq

<one_of_two>:
               	movq	%rdi, %rax
               	movw	$0xa, <rip> # <addr>
               	cmpw	$0x0, <rip> # <addr>
               	jg	<addr>
               	movq	$0x1, (%rax)
               	movq	$0x2, 0x8(%rax)
               	movq	$0x3, 0x10(%rax)
               	retq
               	testl	%esi, %esi
               	je	<addr>
               	movq	$0x4, (%rax)
               	movq	$0x5, 0x8(%rax)
               	movq	$0x6, 0x10(%rax)
               	retq
               	movq	$0x1, (%rax)
               	movq	$0x2, 0x8(%rax)
               	movq	$0x3, 0x10(%rax)
               	retq

<check_one>:
               	movw	$0xa, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	retq

<check_three>:
               	movl	$0x1, %eax
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	movl	$0x4, %esi
               	movl	$0x5, %r8d
               	movl	$0x6, %r9d
               	movw	$0xa, <rip> # <addr>
               	cmpw	$0x0, <rip> # <addr>
               	jg	<addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	imulq	$0x64, <rip>, %rax # <addr>
               	imulq	$0xa, <rip>, %rcx # <addr>
               	addq	%rcx, %rax
               	addq	<rip>, %rax # <addr>
               	retq
               	testl	%edi, %edi
               	je	<addr>
               	movq	%rsi, %rax
               	movq	%r9, %rdx
               	movq	%r8, %rcx
               	jmp	<addr>

<main>:
               	pushq	%rax
               	movl	$0x9, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0x9, %edi
               	callq	<addr>
               	cmpq	$0x1c8, %rax            # imm = 0x1C8
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	xorl	%edi, %edi
               	callq	<addr>
               	cmpq	$0x7b, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
