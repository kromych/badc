
zero_length_array.x64:	file format elf64-x86-64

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
               	movl	$0x3, <rip> # <addr>
               	movw	$0x140a, <rip> # imm = 0x140A
                                                # <addr>
               	movb	$0x1e, <rip> # <addr>
               	movl	$0x1, <rip> # <addr>
               	movw	$0xcdab, <rip> # imm = 0xCDAB
                                                # <addr>
               	movzwq	<rip>, %rax # <addr>
               	andl	$0xff, %eax
               	cmpl	$0xab, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	xorl	%eax, %eax
               	retq
