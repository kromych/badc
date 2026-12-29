
chacha20_block_on_a_local_array.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x61707865, %r10d      # imm = 0x61707865
               	movq	%r10, 0x58(%rsp)
               	movl	$0x3320646e, %r10d      # imm = 0x3320646E
               	movq	%r10, 0x60(%rsp)
               	movl	$0x79622d32, %r10d      # imm = 0x79622D32
               	movq	%r10, 0x68(%rsp)
               	movl	$0x6b206574, %r12d      # imm = 0x6B206574
               	movl	$0x3020100, %ecx        # imm = 0x3020100
               	movl	$0x7060504, %esi        # imm = 0x7060504
               	movl	$0xb0a0908, %r8d        # imm = 0xB0A0908
               	movl	$0xf0e0d0c, %r9d        # imm = 0xF0E0D0C
               	movl	$0x13121110, %r13d      # imm = 0x13121110
               	movl	$0x17161514, %r15d      # imm = 0x17161514
               	movl	$0x1b1a1918, %r14d      # imm = 0x1B1A1918
               	movl	$0x1f1e1d1c, %ebp       # imm = 0x1F1E1D1C
               	movl	$0x1, %eax
               	movl	$0x9000000, %edx        # imm = 0x9000000
               	movl	$0x4a000000, %edi       # imm = 0x4A000000
               	xorl	%ebx, %ebx
               	xorl	%r10d, %r10d
               	movq	%r10, 0x50(%rsp)
               	cmpl	$0xa, %r10d
               	jge	<addr>
               	movq	0x58(%rsp), %r10
               	addl	%ecx, %r10d
               	xorl	%r10d, %eax
               	rorl	$0x10, %eax
               	addl	%eax, %r13d
               	xorl	%r13d, %ecx
               	rorl	$0x14, %ecx
               	addl	%ecx, %r10d
               	movq	%r10, 0x58(%rsp)
               	xorl	%r10d, %eax
               	rorl	$0x18, %eax
               	addl	%eax, %r13d
               	xorl	%r13d, %ecx
               	rorl	$0x19, %ecx
               	movq	0x60(%rsp), %r10
               	addl	%esi, %r10d
               	xorl	%r10d, %edx
               	rorl	$0x10, %edx
               	leal	(%r15,%rdx), %r11d
               	xorl	%r11d, %esi
               	rorl	$0x14, %esi
               	leal	(%r10,%rsi), %r15d
               	xorl	%r15d, %edx
               	rorl	$0x18, %edx
               	leal	(%r11,%rdx), %r10d
               	movq	%r10, 0x48(%rsp)
               	xorl	%r10d, %esi
               	rorl	$0x19, %esi
               	movq	0x68(%rsp), %r10
               	addl	%r8d, %r10d
               	xorl	%r10d, %edi
               	rorl	$0x10, %edi
               	addl	%edi, %r14d
               	xorl	%r14d, %r8d
               	rorl	$0x14, %r8d
               	addl	%r8d, %r10d
               	movq	%r10, 0x68(%rsp)
               	xorl	%r10d, %edi
               	rorl	$0x18, %edi
               	addl	%edi, %r14d
               	xorl	%r14d, %r8d
               	rorl	$0x19, %r8d
               	leal	(%r12,%r9), %r10d
               	xorl	%r10d, %ebx
               	rorl	$0x10, %ebx
               	leal	(%rbp,%rbx), %r11d
               	xorl	%r11d, %r9d
               	rorl	$0x14, %r9d
               	leal	(%r10,%r9), %r12d
               	xorl	%r12d, %ebx
               	rorl	$0x18, %ebx
               	leal	(%r11,%rbx), %ebp
               	xorl	%ebp, %r9d
               	rorl	$0x19, %r9d
               	movq	0x58(%rsp), %r10
               	addl	%esi, %r10d
               	xorl	%r10d, %ebx
               	rorl	$0x10, %ebx
               	addl	%ebx, %r14d
               	xorl	%r14d, %esi
               	rorl	$0x14, %esi
               	leal	(%r10,%rsi), %r11d
               	movq	%r11, 0x58(%rsp)
               	xorl	%r11d, %ebx
               	rorl	$0x18, %ebx
               	addl	%ebx, %r14d
               	xorl	%r14d, %esi
               	rorl	$0x19, %esi
               	leal	(%r15,%r8), %r10d
               	xorl	%r10d, %eax
               	rorl	$0x10, %eax
               	addl	%eax, %ebp
               	xorl	%ebp, %r8d
               	rorl	$0x14, %r8d
               	leal	(%r10,%r8), %r11d
               	movq	%r11, 0x60(%rsp)
               	xorl	%r11d, %eax
               	rorl	$0x18, %eax
               	addl	%eax, %ebp
               	xorl	%ebp, %r8d
               	rorl	$0x19, %r8d
               	movq	0x68(%rsp), %r10
               	addl	%r9d, %r10d
               	xorl	%r10d, %edx
               	rorl	$0x10, %edx
               	leal	(%r13,%rdx), %r15d
               	xorl	%r15d, %r9d
               	rorl	$0x14, %r9d
               	leal	(%r10,%r9), %r11d
               	movq	%r11, 0x68(%rsp)
               	xorl	%r11d, %edx
               	rorl	$0x18, %edx
               	leal	(%r15,%rdx), %r13d
               	xorl	%r13d, %r9d
               	rorl	$0x19, %r9d
               	leal	(%r12,%rcx), %r15d
               	xorl	%r15d, %edi
               	rorl	$0x10, %edi
               	movq	0x48(%rsp), %r10
               	addl	%edi, %r10d
               	xorl	%r10d, %ecx
               	rorl	$0x14, %ecx
               	leal	(%r15,%rcx), %r12d
               	xorl	%r12d, %edi
               	rorl	$0x18, %edi
               	leal	(%r10,%rdi), %r15d
               	xorl	%r15d, %ecx
               	rorl	$0x19, %ecx
               	movq	0x50(%rsp), %r10
               	incl	%r10d
               	movq	%r10, 0x50(%rsp)
               	cmpl	$0xa, %r10d
               	jl	<addr>
               	movq	0x58(%rsp), %r10
               	addl	$0x61707865, %r10d      # imm = 0x61707865
               	movq	0x60(%rsp), %r11
               	addl	$0x3320646e, %r11d      # imm = 0x3320646E
               	movq	%r10, 0x40(%rsp)
               	addl	$0x79622d32, 0x68(%rsp) # imm = 0x79622D32
               	addl	$0x6b206574, %r12d      # imm = 0x6B206574
               	leal	0x3020100(%rcx), %r10d
               	movq	%r10, 0x60(%rsp)
               	addl	$0x7060504, %esi        # imm = 0x7060504
               	addl	$0xb0a0908, %r8d        # imm = 0xB0A0908
               	addl	$0xf0e0d0c, %r9d        # imm = 0xF0E0D0C
               	addl	$0x13121110, %r13d      # imm = 0x13121110
               	addl	$0x17161514, %r15d      # imm = 0x17161514
               	addl	$0x1b1a1918, %r14d      # imm = 0x1B1A1918
               	addl	$0x1f1e1d1c, %ebp       # imm = 0x1F1E1D1C
               	leal	0x1(%rax), %r10d
               	movq	%r10, 0x58(%rsp)
               	addl	$0x9000000, %edx        # imm = 0x9000000
               	addl	$0x4a000000, %edi       # imm = 0x4A000000
               	xorl	%eax, %eax
               	movq	0x40(%rsp), %r10
               	cmpl	$0xe4e7f110, %r10d      # imm = 0xE4E7F110
               	je	<addr>
               	incl	%eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	cmpl	$0x15593bd1, %r11d      # imm = 0x15593BD1
               	jne	<addr>
               	movl	$0x2, %eax
               	movq	0x68(%rsp), %rcx
               	cmpl	$0x1fdd0f50, %ecx       # imm = 0x1FDD0F50
               	jne	<addr>
               	movl	$0x3, %eax
               	cmpl	$0xc47120a3, %r12d      # imm = 0xC47120A3
               	jne	<addr>
               	movl	$0x4, %eax
               	movq	0x60(%rsp), %rcx
               	cmpl	$0xc7f4d1c7, %ecx       # imm = 0xC7F4D1C7
               	jne	<addr>
               	movl	$0x5, %eax
               	cmpl	$0x368c033, %esi        # imm = 0x368C033
               	jne	<addr>
               	movl	$0x6, %eax
               	cmpl	$0x9aaa2204, %r8d       # imm = 0x9AAA2204
               	jne	<addr>
               	movl	$0x7, %eax
               	cmpl	$0x4e6cd4c3, %r9d       # imm = 0x4E6CD4C3
               	jne	<addr>
               	movl	$0x8, %eax
               	cmpl	$0x466482d2, %r13d      # imm = 0x466482D2
               	jne	<addr>
               	movl	$0x9, %eax
               	cmpl	$0x9aa9f07, %r15d       # imm = 0x9AA9F07
               	jne	<addr>
               	movl	$0xa, %eax
               	cmpl	$0x5d7c214, %r14d       # imm = 0x5D7C214
               	jne	<addr>
               	movl	$0xb, %eax
               	cmpl	$0xa2028bd9, %ebp       # imm = 0xA2028BD9
               	jne	<addr>
               	movl	$0xc, %eax
               	movq	0x58(%rsp), %rcx
               	cmpl	$0xd19c12b5, %ecx       # imm = 0xD19C12B5
               	jne	<addr>
               	movl	$0xd, %eax
               	cmpl	$0xb94e16de, %edx       # imm = 0xB94E16DE
               	jne	<addr>
               	movl	$0xe, %eax
               	cmpl	$0xe883d0cb, %edi       # imm = 0xE883D0CB
               	jne	<addr>
               	movl	$0xf, %eax
               	cmpl	$0x4e3c50a2, %ebx       # imm = 0x4E3C50A2
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
