
zero_length_array_member_marker.x64:	file format elf64-x86-64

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
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0x5a5a5a, <rip> # imm = 0x5A5A5A
                                                # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpl	$0x7, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x28, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x29, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	xorl	%eax, %eax
               	retq
